import kotlin.properties.Delegates

fun helper() {
    val q by mapOf("z" to 1)
    println(q)
}

var topA by Delegates.observable("a") { p, old, new -> println("A $old $new") }

fun main() {
    val m: Map<String, String> = mapOf("n" to "four")
    val n by m
    var x by Delegates.observable(0) { p, old, new -> println("x $old $new") }
    x = 2
    topA = "b"
    helper()
    println(n)
    println(x)
    println(topA)
}
