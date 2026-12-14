// A SAM conversion of a generic `fun interface` whose result is a value class over a reference (`String`): kotlinc
// writes a class for the lambda, with a mangled `make-<hash>` method and a bridge that boxes the result.
fun interface Maker<T> {
    fun make(seed: Int): T
}

@JvmInline
value class Sku(val code: String)

fun <X> useMaker(m: Maker<X>, s: Int): X = m.make(s)

fun main() {
    val m = Maker<Sku> { seed -> Sku("s$seed") }
    println(m.make(5).code)
    println(useMaker(Maker<Sku> { Sku("u" + it) }, 2).code)
}
