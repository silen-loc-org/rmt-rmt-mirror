class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
    class Holder(val item: Outer.In)
    fun wrap(i: In): Holder = Holder(i)
}
fun Outer.In.double(): Int = value() * 2
fun main() {
    val o = Outer(4)
    val h = o.wrap(o.In(6))
    println(h.item.value())
    println(o.In(2).double())
}
