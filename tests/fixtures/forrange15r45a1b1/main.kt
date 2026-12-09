// An empty reversed constant `Char` progression writes only a `nop` on the loop's line; an empty `Long` one keeps
// its guard (row 15r45a1b1). Probe `e1b` (kotlinc output). Each loop is on its own line (a same-line loop is row 15r45a1b2).
fun e1() {
    for (c in ('a'..'e').reversed()) print(c)
    println("e1")
}
fun e3() {
    print("x")
    for (c in ('d'..'a').reversed()) print(c)
    print("y")
}
fun e4() {
    for (c in ('z'..'y').reversed()) print(c)
    println("e4")
}
fun e5() {
    print("x")
    for (x in (5L..4L).reversed()) print(x)
    print("y")
}
fun e6() {
    for (x in (0L..-3L).reversed()) print(x)
    println("e6")
}
fun e7() {
    for (x in (5L..4L).reversed()) print(x)
    for (x in (-3L..0L).reversed()) print(x)
    println("e7")
}
fun main() { e1(); e3(); e4(); e5(); e6(); e7() }
