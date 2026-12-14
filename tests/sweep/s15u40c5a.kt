// A SAM conversion of a generic `fun interface` whose result is a value class over a reference: the lambda is a
// class with a mangled method and a boxing bridge (row 15u40c5a).
fun interface Maker<T> {
    fun make(seed: Int): T
}

@JvmInline
value class Sku(val code: String)

@JvmInline
value class Label(val text: String)

fun <X> useMaker(m: Maker<X>, s: Int): X = m.make(s)

fun <X> several(m: Maker<X>, n: Int): List<X> = (0 until n).map { m.make(it) }

fun main() {
    val maker = Maker<Label> { seed -> Label("L$seed") }
    println(maker.make(3).text)
    println(useMaker(Maker<Sku> { Sku("u" + it) }, 2).code)
    println(several(Maker<Sku> { Sku("n$it") }, 3).map { it.code })
    val twice = Maker<Label> { Label("t" + (it * 2)) }
    println(twice.make(21).text + maker.make(0).text)
    val nothing: Maker<Sku> = Maker { Sku("x") }
    println(nothing.make(9).code.length)
    val base = "b"
    val captured = Maker<Sku> { Sku(base + it) }
    println(captured.make(4).code)
    listOf(1, 2).forEach { n ->
        val inner = Maker<Sku> { Sku("n" + it + n) }
        println(inner.make(5).code)
    }
}
