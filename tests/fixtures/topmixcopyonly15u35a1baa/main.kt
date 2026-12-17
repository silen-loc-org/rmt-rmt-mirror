import kotlin.properties.Delegates

var topObs by Delegates.observable(1) { p, old, new -> println("obs $old $new") }

fun main() {
    val m: Map<String, Int> = mapOf("n" to 4)
    val n by m
    println(n)
    topObs = 3
    println(topObs)
}
