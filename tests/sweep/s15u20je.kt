typealias Pair2 = Pair<Outer.In, Int>
class Outer(val base: Int) {
    inner class In(val k: Int) {
        fun value(): Int = k + base
    }
    fun many(vararg xs: In): Int = xs.size + base
    fun sel(p: Pair2): Int = p.first.k
    fun run(f: In.() -> Int, i: In): Int = i.f()
    fun wrap(): Pair2 = Pair(In(4), 5)
}
fun main() {
    val o = Outer(2)
    println(o.many(o.In(1), o.In(2)))
    println(o.sel(o.wrap()))
    println(o.run({ value() * 3 }, o.In(1)))
}
