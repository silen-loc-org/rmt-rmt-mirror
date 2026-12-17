import kotlin.properties.Delegates

var topObs by Delegates.observable(1) { p, old, new -> println("obs $old $new") }

fun main() {
    val m: Map<String, Int> = mapOf("n" to 4)
    val n by m
    var x by Delegates.observable(0) { p, old, new -> println("x $old $new") }
    x = 2
    topObs = 3
    println(n)
    println(x)
    println(topObs)
}
