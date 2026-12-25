#include "../src/diagnostics.h"
#include <cassert>
#include <iostream>
#include <thread>
int main(int argc,char** argv){
    assert(argc==2 || (argc==3 && std::string_view(argv[2])=="--gating"));
    const std::filesystem::path path=argv[1];
    assert(!std::filesystem::exists(path));
    assert(Diag::level.load()==0);
    Diag::write(1,"host","disabled error");
    Diag::write(2,"startup","disabled startup");
    Diag::write(1,"verify.result","disabled test",true);
    Diag::event(3,"sim.decision","disabled {}",1);
    Diag::flush(path);
    assert(Diag::pending.empty() && !std::filesystem::exists(path));
    if(argc==3){
        for(unsigned level=1;level<=4;++level){
            Diag::configure(level);
            for(unsigned severity=1;severity<=4;++severity)
                Diag::event(severity,"sample","severity={}",severity);
            assert(Diag::pending.size()==level);
            Diag::write(2,"verify.check","pass",true);
            assert(Diag::pending.size()==level+(level>=2));
            Diag::flush(path);
            assert(!Diag::io_error && std::filesystem::exists(path));
            const auto size=std::filesystem::file_size(path);
            Diag::write(1,"host","queued");
            Diag::configure(0);
            Diag::write(1,"verify.check","fail",true);
            Diag::flush(path,1);
            assert(Diag::pending.empty() && Diag::warning.empty());
            assert(std::filesystem::file_size(path)==size && !std::filesystem::exists(path.string()+".1"));
        }
        std::filesystem::remove(path);
        std::cout<<"Logging: default silent, four levels, verification filters and disable OK\n";
        return 0;
    }
    Diag::configure(2);
    Diag::write(3,"detail","filtered");
    assert(Diag::pending.empty());
    Diag::write(1,"esp","quoted \"text\"\nline\\");
    assert(Diag::pending.front().find("quoted \\\"text\\\"\\u000aline\\\\")!=std::string::npos);
    Diag::flush(path);
    assert(!Diag::io_error && std::filesystem::file_size(path)>0);
    auto produce=[](){for(int i=0;i<1500;++i)Diag::event(2,"test","i={}",i);};
    {std::jthread a(produce),b(produce);}
    assert(Diag::pending.size()==2048 && Diag::dropped==952);
    Diag::write(1,"alarm","overflow");
    assert(Diag::pending.back().find("\"dropped\":953")!=std::string::npos);
    Diag::flush(path,1);
    assert(!Diag::io_error && std::filesystem::exists(path.string()+".1"));
    Diag::write(2,"test","failure");
    Diag::flush(path/"invalid");
    assert(Diag::io_error);
    Diag::write(2,"test","recovered");
    Diag::flush(path);
    assert(!Diag::io_error);
}
