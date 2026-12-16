import kotlin.properties.Delegates

fun main() {
    var n: Long by Delegates.observable(0L) { _, old, new -> println("$old $new") }
    n = 3L
    var a: Any? by Delegates.observable(null) { _, _, new -> println(new) }
    a = "x"
    println(n)
    println(a)
}
