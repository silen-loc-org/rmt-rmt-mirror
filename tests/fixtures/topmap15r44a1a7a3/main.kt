// Top-level `Map` delegates (row 15r44a1a7a3): `by map` (a `val` by a `Map`, a `var` by a `MutableMap`, a private one), and
// `by` a top-level property that holds a map (a `val` and a `var`), read from `main` and from another function.
val m: Int by mapOf("m" to 4)
val config = mapOf("port" to 8080)
val port: Int by config
val names: MutableMap<String, Any?> = mutableMapOf("name" to "a")
var name: String by names
var n: Int by mutableMapOf<String, Int>("n" to 2)
private val secret: String by mapOf("secret" to "s")
private var count: Long by mutableMapOf("count" to 1L)

fun show() {
    println(port)
    println(name)
    name = "c"
    println(name)
}

fun main() {
    println(m)
    println(n)
    n = 5
    println(n)
    println(secret)
    println(count)
    count = 7L
    println(count)
    show()
}
