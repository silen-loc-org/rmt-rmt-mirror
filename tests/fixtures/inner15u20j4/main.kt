class Outer(val base: Int) {
    inner class Mid(val m: Int) {
        inner class Leaf(val l: Int) {
            fun v(): Int = base + m + l
        }
        fun leaf(x: Leaf): Int = x.v()
        fun make(): Leaf = Leaf(1)
    }
    fun mid(m: Mid): Int = m.m
}
fun main() {
    val o = Outer(2)
    val mid = o.Mid(3)
    println(o.mid(mid))
    println(mid.leaf(mid.make()))
}
