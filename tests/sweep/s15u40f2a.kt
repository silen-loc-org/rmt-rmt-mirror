// A safe read of a value class over a primitive from a generic call (`pm[k]?.value`, a `Pct?` read from an erased `Object`
// is cast and unboxed where it is not null), and an elvis of a generic call's value class over a reference (`m[k] ?: "x"`)
// typed `Any` (row 15u40f2a). A value class receiver of an erased type parameter (`Sku("q") to Pct(3)`) is boxed.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

fun main() {
    val n = listOf(1, 2, 3).size
    val pctMap = mapOf(Sku("q") to Pct(n))
    println(pctMap[Sku("q")]?.value)
    println(pctMap[Sku("r")]?.value ?: -1)
    val m: Map<String, Sku> = mapOf("a" to Sku("x"))
    val x: Any = m["z"] ?: "x"
    println(x)
    val y: Any = m["a"] ?: "y"
    println(y)
    val pm = mapOf("k" to Pct(n))
    val z: Any = pm["z"] ?: 4
    println(z)
    println("p ${pm["k"]?.value} ${pm["z"]?.value ?: 9}")
    val pair = Sku("p") to Pct(5)
    println(pair)
}
