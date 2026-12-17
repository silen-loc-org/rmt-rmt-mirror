import kotlin.properties.Delegates

var topObs by Delegates.observable(1) { p, old, new -> println("obs $old $new") }

fun main() {
    var x by Delegates.observable(0) { p, old, new -> println("x $old $new") }
    x = 2
    topObs = 3
    println(x)
    println(topObs)
}
