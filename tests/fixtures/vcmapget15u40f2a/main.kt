@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

fun main() {
    val pctMap = mapOf(Sku("q") to Pct(3))
    println(pctMap[Sku("q")]?.value)
    println(pctMap[Sku("r")]?.value ?: -1)
    val m: Map<String, Sku> = mapOf("a" to Sku("x"))
    val x: Any = m["z"] ?: "x"
    println(x)
    val pm = mapOf("k" to Pct(3))
    val y: Any = pm["z"] ?: 4
    println(y)
    println(pm["k"]?.value)
    val p: Pct? = pm["k"]
    println(p?.value ?: 7)
}
