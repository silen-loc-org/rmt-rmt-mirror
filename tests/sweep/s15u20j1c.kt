// Sweep of row 15u20j1c: a type argument of an inner class of a generic class (`List<In>` in `Outer<U>`): a
// property, a result, a nested argument, a `Map` value, a parameter, and a top-level `List<Outer<String>.In>`.
class Outer<U>(val u: U) {
    inner class In(val k: Int) {
        fun get(): Int = k + 1
    }

    val all: List<In> = listOf(In(1), In(2))
    val nested: List<List<In>> = listOf(listOf(In(4)))

    fun first(): List<In> = all.take(1)

    fun pairs(): Map<String, In> = mapOf("a" to In(5))

    fun total(xs: List<In>): Int = xs.sumOf { it.k }
}

val many: List<Outer<String>.In> = listOf(Outer("a").In(1), Outer("b").In(2))

fun found(): List<Outer<String>.In> = many

fun main() {
    val o = Outer("x")
    println(o.all.size)
    println(o.nested[0][0].k)
    println(o.first()[0].get())
    println(o.pairs()["a"]!!.get())
    println(o.total(o.all))
    println(many.size)
    println(found()[1].get())
}
