// `kotlin.Result` read back from a generic position (row 15u39c5a): a `Box<T>` property, a map's values, a `mapNotNull`
// over a single-element list, a `Pair` in a list, an `arrayOf` `forEach`, and a `Set` count. Each read unboxes the value.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
class Box<T>(val v: T)
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    val b = Box(r)
    println(b.v.getOrDefault("d"))
    val m = mapOf(1 to r, 2 to f)
    println(m.values.map { it.getOrNull() })
    println(listOf(r).mapNotNull { it.getOrNull() })
    println(listOf(Pair(r, 1)).map { it.first.getOrDefault("d") })
    arrayOf(r, f).forEach { println(it.isSuccess) }
    println(setOf(f).count { it.isFailure })
}
