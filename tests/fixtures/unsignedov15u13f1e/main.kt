fun g(v: UInt) { println("ui " + v) }
fun g(v: ULong) { println("ul " + v) }
fun main() {
    g(5u)
    g(5uL)
}
