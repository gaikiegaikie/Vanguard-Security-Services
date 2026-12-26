#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include "game_ui.hpp"

// VISE owns phone events and BuckMe access. ViceHook owns the character scripts.
// One outstanding transaction. Prices and results use whole game dollars.
struct Channel { LONG phone, request, heartbeat, balance, contact, shield, screen,gear,parts[4],phoneOpen; };
static HANDLE mapping;
static Channel* link;
static const vise_host_api_v1* host;
static vise_handle_t subscription;
static vise_gameui_api_v1 ui;
static uint32_t contact;
static ULONGLONG retry, refresh;
// Positive requests debit BuckMe.
static int64_t bankCall(uint64_t native, uint64_t arg) {
    vise_native_ctx_v1 c{};
    c.size=sizeof c;
    c.arg_count=1;
    c.args[0]=arg;
    if(host->invoke_native(host->ctx,native,&c)!=VISE_OK || !c.return_count) return -1;
    return static_cast<int64_t>(c.returns[0]);
}
static int64_t buckMeBalance() { return bankCall(0x5649534542414E4Bull,0); }
// Custom radar sprite via the VISE game UI API. One style, one marker per SUV.
static uint32_t shieldSprite, shieldStyle;
static ULONGLONG nextShield;
static void registerShield(ULONGLONG now) {
    if(shieldStyle || now<nextShield || !ui.available ||
       ui.size<offsetof(vise_gameui_api_v1,map_sprite_add)+sizeof ui.map_sprite_add ||
       !ui.map_sprite_add || !ui.map_style_add) return;
    nextShield=now+3000;
    if(!shieldSprite){
        static uint8_t icon[64*64*4];
        for(int y=0;y<64;y++)for(int x=0;x<64;x++){
            // Gold V on a graphite shield.
            int d=x<32?32-x:x-32;
            int h=y+d;
            bool bright=d<=20 && h>=36 && h<47;
            auto p=icon+(64*y+x)*4;
            p[0]=bright?255:12;p[1]=bright?187:15;p[2]=bright?51:20;p[3]=255;
        }
        vise_gameui_map_sprite_v1 sprite{};
        sprite.size=sizeof sprite;sprite.name="vss_dispatch_shield";
        sprite.width=sprite.height=64;sprite.rgba=icon;
        sprite.shape=VISE_GAMEUI_MAP_SPRITE_SHAPE_SHIELD;
        sprite.fit=VISE_GAMEUI_MAP_SPRITE_FIT_COVER;
        sprite.flags=VISE_GAMEUI_MAP_SPRITE_RIM|VISE_GAMEUI_MAP_SPRITE_RIM_COLOR;
        sprite.rim_width=5;sprite.rim_color=0xFFB632;
        uint32_t id=0;
        if(ui.map_sprite_add(ui.ctx,&sprite,&id)!=VISE_OK||!id)return;
        shieldSprite=id;
    }
    vise_gameui_map_style_v1 style{};
    style.size=sizeof style;style.name="vss_dispatch_route";style.sprite=shieldSprite;
    style.flags=VISE_GAMEUI_MAP_STYLE_SCALE;style.scale=1.1f;
    uint32_t id=0;
    if(ui.map_style_add(ui.ctx,&style,&id)==VISE_OK && id){
        shieldStyle=id;
        InterlockedExchange(&link->shield,static_cast<LONG>(id));
    }
}
static uint32_t tile;
static uint64_t picture;
static bool claimed;
// This runs even when the separate ViceHook script yields for model loading.
static constexpr uint32_t controlHash(const char* p){
    uint32_t h=0;
    while(*p){h+=static_cast<unsigned char>(*p++);h+=h<<10;h^=h>>6;}
    h+=h<<3;h^=h>>11;return h+(h<<15);
}
static_assert(controlHash("input_move_lr")==0x4D8FB4C1u);
static void capturePhone(){
    static constexpr const char* names[]={
        "input_cellphone_up","input_cellphone_down","input_cellphone_left","input_cellphone_right",
        "input_cellphone_select","input_cellphone_cancel","input_cellphone_option","input_cellphone_extra_option",
        "input_phone_up","input_phone_down","input_phone_left","input_phone_right","input_phone_select","input_phone_cancel",
        "input_frontend_up","input_frontend_down","input_frontend_left","input_frontend_right",
        "input_frontend_accept","input_frontend_cancel","input_frontend_rdown","input_frontend_rright",
        "input_game_menu_accept","input_game_menu_cancel","input_phone"
    };
    for(auto name:names)for(int group=0;group<=2;group+=2){
        vise_native_ctx_v1 c{};
        c.size=sizeof c;c.arg_count=3;c.args[0]=group;c.args[1]=controlHash(name);c.args[2]=1;
        host->invoke_native(host->ctx,0xF863094301664992ull,&c);
    }
}
static unsigned tailFrames;
static void phoneTick(ULONGLONG now){
    if(now>=retry && (!picture || !tile || !contact)){
        retry=now+1250;
        auto dll=GetModuleHandleW(L"vise_core.dll");
        using GetUI=int (__cdecl*)(void*,uint32_t);
        auto api=dll ? reinterpret_cast<GetUI>(GetProcAddress(dll,"vise_core_get_gameui_api")) : nullptr;
        vise_gameui_api_v1 candidate{};
        if(api && api(&candidate,sizeof candidate) && candidate.version==1 && candidate.available &&
           candidate.size>=offsetof(vise_gameui_api_v1,phone_contact_callable_poll)+sizeof candidate.phone_contact_callable_poll){
            ui=candidate;
            if(!picture && ui.picture_rgba){
                static uint8_t rgba[128*128*4];
                for(int y=0;y<128;y++)for(int x=0;x<128;x++){
                    const int dx=x<64?64-x:x-64,dy=y<64?64-y:y-64;
                    const int lower=y>70?y-70:0;
                    const bool shield=y>=16+dx/3 && dx<=44 && y<112 && dx*42+lower*lower<1860;
                    const int h=y+dx;
                    const bool stripe=shield && dx<=34 && (h>=79&&h<94);
                    auto p=rgba+(y*128+x)*4;
                    p[0]=stripe?8:shield?248:15;p[1]=stripe?10:shield?182:17;p[2]=stripe?12:shield?52:21;
                    p[3]=dx*dx+dy*dy<4096?255:0;
                }
                uint64_t key=0;
                if(ui.picture_rgba(ui.ctx,"vss_gold_shield",128,128,rgba,sizeof rgba,&key)==VISE_OK)picture=key;
            }
            if(picture && !tile && ui.phone_app_add && ui.phone_app_poll){
                uint32_t id=0;
                auto status=ui.phone_app_add(ui.ctx,"vss_dispatch","VSS",picture,&id);
                if(status==VISE_OK || status==VISE_ERR_UNAVAILABLE)tile=id;
            }
            if(!contact && picture && ui.phone_contact_callable_add && ui.phone_contact_callable_poll){
                uint32_t id=0;
                vise_gameui_phone_contact_opts_v1 opts{};
                opts.size=sizeof opts;opts.subtitle="Bodyguard contracts";opts.icon_key=picture;
                if(ui.phone_contact_callable_add(ui.ctx,0,"Vanguard Security Services",&opts,&id)==VISE_OK)contact=id;
            }
            InterlockedExchange(&link->contact,tile?2:contact?1:0);
        }
    }
    int32_t phoneOpen=0;
    const bool phoneKnown=ui.phone_is_open && ui.phone_is_open(ui.ctx,&phoneOpen)==VISE_OK;
    InterlockedExchange(&link->phoneOpen,phoneKnown && phoneOpen!=0);
    bool launch=false;
    if(tile){
        uint32_t opened=0;
        launch=ui.phone_app_poll(ui.ctx,tile,&opened)==VISE_OK && opened==tile;
    }
    if(contact){
        vise_gameui_phone_contact_event_v1 event{};
        event.size=sizeof event;
        if(ui.phone_contact_callable_poll(ui.ctx,contact,&event)==VISE_OK && event.contact_id==contact &&
           (event.kind==VISE_GAMEUI_PHONE_CONTACT_EVENT_CALL || event.kind==VISE_GAMEUI_PHONE_CONTACT_EVENT_SELECT))launch=true;
    }
    if(launch && !claimed && !tailFrames){
        claimed=true;
        InterlockedExchange(&link->screen,1);
        InterlockedExchange(&link->phone,1);
    }else if(claimed){
        const bool closed=phoneKnown && !phoneOpen;
        if(closed || !InterlockedCompareExchange(&link->screen,0,0)){
            if(tile && ui.phone_overlay_set)ui.phone_overlay_set(ui.ctx,tile,0,nullptr);
            claimed=false;
            InterlockedExchange(&link->screen,0);
        }
    }
}
static void updateCapture(){
    if(claimed){
        tailFrames=3;
        vise_gameui_phone_state_v1 state{};
        state.size=sizeof state;
        // A home-grid rebuild discards the overlay. Do not replace another app.
        if(tile && ui.phone_overlay_set && (!ui.phone_screen_state ||
            (ui.phone_screen_state(ui.ctx,&state)==VISE_OK && state.home_active &&
             !state.overlay_token && !state.native_overlay_busy))){
            ui.phone_overlay_set(ui.ctx,tile,1,"Vanguard Security Services");
        }
    }else if(tailFrames){--tailFrames;}else return;
    capturePhone();
}
static void VISE_CALL tick(void*,double) {
    const auto now=GetTickCount64();
    phoneTick(now);
    updateCapture();
    registerShield(now);
    // VISE asynchronous inventory grant. Verify possession later.
    const auto item=static_cast<uint32_t>(InterlockedCompareExchange(&link->gear,0,0));
    if(item){
        vise_native_ctx_v1 c{}; c.size=sizeof c; c.arg_count=5;
        for(int i=0;i<2;++i)c.args[i]=uint32_t(link->parts[2*i])|(uint64_t(uint32_t(link->parts[2*i+1]))<<32);
        c.args[2]=item; c.args[3]=1; c.args[4]=2;
        host->invoke_native(host->ctx,0x5649534547495631ull,&c);
        InterlockedExchange(&link->gear,0);
    }
    const LONG cost=InterlockedCompareExchange(&link->request,0,0);
    if(cost>0 && cost<=999999999 && InterlockedCompareExchange(&link->request,-1,cost)==cost) {
        const auto before=buckMeBalance();
        LONG result=-4;
        if(before>=cost) {
            const auto paid=bankCall(0x56495345424B4442ull,cost);
            if(paid==cost) {
                result=-2;
                // Native booking may be visible in the game's UI a tick later.
                InterlockedExchange(&link->balance,static_cast<LONG>(before-cost));
                refresh=now+1500;
            } else if(paid==0) result=-3;
        } else if(before>=0) result=-3;
        InterlockedExchange(&link->request,result);
    }
    if(now>=refresh) {
        refresh=now+1500;
        InterlockedExchange(&link->balance,static_cast<LONG>(buckMeBalance()));
    }
    InterlockedIncrement(&link->heartbeat);
}
static void cleanup(){
    if(claimed && tile && ui.phone_overlay_set)ui.phone_overlay_set(ui.ctx,tile,0,nullptr);
    claimed=false;tailFrames=0;
    if(link) UnmapViewOfFile(link);
    if(mapping) CloseHandle(mapping);
    link=nullptr; mapping=nullptr;
}
VISE_PLUGIN_ENTRY(const vise_host_api_v1* h,vise_plugin_info_v1* info) {
    if(!vise_host_compatible(h)||!h->register_tick||!h->invoke_native) return VISE_ERR_ABI_MISMATCH;
    *info={sizeof(*info),VISE_ABI_MAJOR,VISE_ABI_MINOR,{"Vanguard Security Services",26},{"V1.0",4},{"Gaikie",6}};
    host=h;
    wchar_t name[80];
    swprintf_s(name,L"Local\\EliteSecurity_v8_%lu",GetCurrentProcessId());
    mapping=CreateFileMappingW(INVALID_HANDLE_VALUE,nullptr,PAGE_READWRITE,0,sizeof(Channel),name);
    if(!mapping) return VISE_ERR_INTERNAL;
    link=static_cast<Channel*>(MapViewOfFile(mapping,FILE_MAP_WRITE,0,0,sizeof(Channel)));
    if(!link){cleanup();return VISE_ERR_INTERNAL;}
    InterlockedExchange(&link->balance,-1);
    auto result=h->register_tick(h->ctx,tick,nullptr,&subscription);
    if(result!=VISE_OK) cleanup();
    return result;
}
VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* h) {
    if(h->unregister_tick) h->unregister_tick(h->ctx,subscription);
    cleanup();
}
