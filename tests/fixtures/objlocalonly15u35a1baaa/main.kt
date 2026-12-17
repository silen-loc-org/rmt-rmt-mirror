import kotlin.properties.Delegates

object Counter {
    fun run(): Int {
        var total by Delegates.observable(0) { _, old, new -> println("total $old -> $new") }
        for (i in 1..3) total += i
        return total
    }
}

fun main() {
    println(Counter.run())
}
