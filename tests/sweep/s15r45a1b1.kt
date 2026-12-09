fun e1() {
    for (c in ('a'..'e').reversed()) print(c)
    println("e1")
}
fun e3() {
    for (c in ('d'..'a').reversed()) print(c)
    println("e3")
}
fun e5() {
    for (x in (5L..4L).reversed()) print(x)
    println("e5")
}
fun e6() {
    for (x in (0L..-3L).reversed()) print(x)
    println("e6")
}
fun main() { e1(); e3(); e5(); e6() }
