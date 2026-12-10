@JvmInline value class Sku(val code: String)
fun mk(n: Int): Sku = Sku("s$n")
fun get(x: Sku): Int = x.code.length
fun <X> app(f: (String) -> X, u: String): X = f(u)
fun main() {
    val mk2: (String) -> Sku = ::Sku
    println(get(mk2("ab")))
    println(get(app(::Sku, "ab")))
}
