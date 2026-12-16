import kotlin.properties.Delegates

fun main() {
    var n by Delegates.observable(1) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
    n = 2
    n = 3
    println(n)
}
