/* smallest MCP stdio server: answers initialize, tools/list, ping; ends when stdin closes */
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(void){ char *l=0; size_t n=0; setvbuf(stdout,0,_IOLBF,0);
  while(getline(&l,&n,stdin)>0){ char id[80]="",*p=strstr(l,"\"id\":"); if(!p) continue; p+=5; int i=0; while(*p&&*p!=','&&*p!='}'&&i<79) id[i++]=*p++; id[i]=0;
    if(strstr(l,"\"initialize\"")) printf("{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{\"tools\":{}},\"serverInfo\":{\"name\":\"t\",\"version\":\"1\"}}}\n",id);
    else if(strstr(l,"\"tools/list\"")) printf("{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":{\"tools\":[{\"name\":\"one\",\"description\":\"d\",\"inputSchema\":{\"type\":\"object\"}}]}}\n",id);
    else printf("{\"jsonrpc\":\"2.0\",\"id\":%s,\"result\":{}}\n",id); }
  return 0; }
