// An empty constant ascending `Int` loop (row 15r45a6c): kotlinc writes no loop, only a `nop` on the loop's line.
// Probes e1, e2, e9, e10.
fun f() { for (i in 5..4 step 1) print(i) }
fun g() { print("x"); for (i in 5..4 step 1) print(i) }
fun h() { for (i in 5..4) print(i) }
fun k() { print("x"); for (i in 5..4) print(i) }
fun main() { f(); println("x"); g(); println(); h(); k(); println() }
