// Test fixture only. Never ship the test DLL in plugins.
#include <windows.h>
#include <cstring>
#include "game_ui.hpp"
static vise_tick_fn callback;
static int wallet=1300, bank=1, unexpected=0;
static uint32_t event;
static int captures,overlay;
static vise_status_t phoneOpen(void*,int32_t* open){*open=1;return VISE_OK;}
static vise_status_t setOverlay(void*,uint32_t token,int32_t active,const char*){overlay=active?int(token):0;return VISE_OK;}
static vise_status_t reg(void*,vise_tick_fn fn,void*,vise_handle_t* out){
    callback=fn;*out={1,1};return VISE_OK;
}
static vise_status_t invoke(void*,uint64_t hash,vise_native_ctx_v1* c){
    if(hash==0xF863094301664992ull && c->arg_count==3 && (c->args[0]==0||c->args[0]==2) && c->args[1] && c->args[2]==1){++captures;return VISE_OK;}
    if(hash==0x5649534542414E4Bull && c->arg_count==1 && c->args[0]==0){
        c->returns[0]=bank;
    } else if(hash==0x56495345424B4442ull && c->arg_count==1 && c->args[0]>0){
        int paid=c->args[0]<=static_cast<uint64_t>(bank)?int(c->args[0]):0;
        bank-=paid;
        c->returns[0]=paid;
    } else {
        ++unexpected;
        return VISE_ERR_INVALID_ARG;
    }
    c->return_count=1;
    return VISE_OK;
}
static vise_status_t add(void*,uint32_t,const char* name,const vise_gameui_phone_contact_opts_v1* opts,uint32_t* id){
    if(opts->icon_key!=701||strcmp(name,"Vanguard Security Services")||opts->size!=sizeof(*opts))return VISE_ERR_INVALID_ARG;
    *id=72;return VISE_OK;
}
static vise_status_t poll(void*,uint32_t id,vise_gameui_phone_contact_event_v1* ev){
    ev->contact_id=id;ev->kind=event;event=0;return VISE_OK;
}
static vise_status_t icon(void*,const char*,uint32_t w,uint32_t h,const uint8_t* p,size_t bytes,uint64_t* key){
    if(!p||bytes!=w*h*4)return VISE_ERR_INVALID_ARG;
    *key=701;return VISE_OK;
}
static vise_status_t app(void*,const char* slug,const char* name,uint64_t key,uint32_t* id){
    if(key!=701||strcmp(slug,"vss_dispatch")||strcmp(name,"VSS"))return VISE_ERR_INVALID_ARG;
    *id=77;return VISE_OK;
}
static vise_status_t launch(void*,uint32_t id,uint32_t* out){
    *out=event==8?id:0;if(*out)event=0;return VISE_OK;
}
static vise_status_t sprite(void*,const vise_gameui_map_sprite_v1* s,uint32_t* out){
    if(!s->rgba||s->shape!=VISE_GAMEUI_MAP_SPRITE_SHAPE_SHIELD)return VISE_ERR_INVALID_ARG;
    *out=500;return VISE_OK;
}
static vise_status_t style(void*,const vise_gameui_map_style_v1* s,uint32_t* out){
    if(s->sprite!=500)return VISE_ERR_INVALID_ARG;
    *out=501;return VISE_OK;
}
extern "C" __declspec(dllexport) int vise_core_get_gameui_api(void* buf,uint32_t n){
    if(n!=sizeof(vise_gameui_api_v1))return 0;
    auto ui=static_cast<vise_gameui_api_v1*>(buf);
    ui->version=1;ui->size=n;ui->available=1;
    ui->phone_is_open=phoneOpen;ui->phone_overlay_set=setOverlay;ui->picture_rgba=icon;ui->phone_app_add=app;ui->phone_app_poll=launch;
    ui->map_sprite_add=sprite;ui->map_style_add=style;
    ui->phone_contact_callable_add=add;ui->phone_contact_callable_poll=poll;return 1;
}
extern "C" __declspec(dllexport) int simulate(HMODULE phone,int action){
    static vise_host_api_v1 h{};
    if(action==-6)return captures;
    if(action==-7)return overlay;
    if(action==-3)return wallet;
    if(action==-4)return unexpected;
    if(action==-5)return bank=8;
    if(action==-8)return bank=156000;
    if(action==-1){
        h.size=sizeof h;h.abi_major=1;h.abi_minor=10;h.register_tick=reg;h.invoke_native=invoke;
        vise_plugin_info_v1 info{};
        auto init=reinterpret_cast<vise_plugin_entry_fn>(GetProcAddress(phone,"vise_plugin_init"));
        if(!init||init(&h,&info)!=VISE_OK||!callback)return -999;
    }else if(action==-2){
        auto quit=reinterpret_cast<vise_plugin_shutdown_fn>(GetProcAddress(phone,"vise_plugin_shutdown"));
        if(quit)quit(&h);
    }else{event=action;callback(nullptr,0.016);}
    return bank;
}
