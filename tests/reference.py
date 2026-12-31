import random,time,simulation
from misc import vars as v,environment as e,func
random.seed(42)
simulation.restart_world()
start=time.perf_counter()
for t in range(1000):
 v.global_vars['temp']=func.weather_simulation(t)
 simulation.calculate_surface()
 if t+1 in [1,10,50,100,250,500,1000]:
  b=[o for o in v.active_bots if v.world_grid[o.position[1]][o.position[0]] is o]
  print(t+1,len(b),len(v.active_food),sum(o.food for o in b),sum(o.ptr for o in b),sum(e.signal_map),sum(e.humidity_map),sum(o.__class__.__name__=='Predator' for o in b),flush=True)
print(time.perf_counter()-start)
# FNV-1a on ordered living bots, then food in row-major order and environment.
digest=14695981039346656037
def feed(value):
    global digest
    digest=((digest ^ value)*1099511628211) & ((1<<64)-1)
for o in b:
    x,y=o.position
    for value in [y*160+x,o.ptr,o.food,o.count_of_life,o.count_of_reproduce,int(o.__class__.__name__=='Predator'),*o.color,*o.genome]:
        feed(value)
for y,row in enumerate(v.world_grid):
    for x,o in enumerate(row):
        if o.__class__.__name__=='Food':
            for value in [y*160+x,o.genome_number,*o.color]:
                feed(value)
for layer in [e.humidity_map,e.signal_map,v.neighbor_grid]:
    for value in layer:
        feed(value)
print(digest)
