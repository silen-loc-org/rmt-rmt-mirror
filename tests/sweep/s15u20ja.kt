class Outer(private val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
    private val secret: In? = null
    private var slot: In = In(3)
    fun maybe(x: In?): Int = x?.value() ?: -1
    fun table(m: Map<String, In>): Int = m.values.sumOf { it.value() }
    fun apply(f: (In) -> Int): Int = f(slot)
    fun swap(next: In): In {
        val old = slot
        slot = next
        return old
    }
    fun pick(a: In, b: In = In(9)): In = if (a.k > b.k) a else b
    fun peek(): In? = secret
}

fun main() {
    val o = Outer(10)
    println(o.maybe(null))
    val fresh = o.In(5)
    println(o.maybe(o.swap(fresh)))
    val one = o.In(1)
    println(o.table(mapOf("a" to o.pick(one))))
    println(o.apply { it.value() * 2 })
    println(o.peek() == null)
}
