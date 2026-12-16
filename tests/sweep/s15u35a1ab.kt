import kotlin.properties.Delegates

fun main() {
    var n by Delegates.vetoable(1) { prop, old, new ->
        println("${prop.name}: $old -> $new")
        new >= 0
    }
    n = 2
    n = -3
    println(n)
    var s by Delegates.observable("a") { _, old, new -> println("$old|$new") }
    s = "b"
    println(s)
    var b by Delegates.observable(false) { _, _, new -> println(new) }
    b = true
    println(b)
    var l by Delegates.observable(5L) { _, _, _ -> }
    l = 9L
    println(l)
    var d by Delegates.observable(1.5) { _, _, _ -> }
    d = 2.5
    println(d)
}
