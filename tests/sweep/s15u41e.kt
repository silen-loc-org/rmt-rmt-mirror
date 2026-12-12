import kotlin.properties.Delegates

class Gauge(val name: String, start: Int) {
    var level: Int by Delegates.observable(start) { _, old, new ->
        println("$name: $old -> $new")
    }

    fun bump(by: Int) {
        level = level + by
    }

    fun report(): String = "$name=$level"

    companion object {
        const val LIMIT = 9
        var made = 0

        fun create(name: String): Gauge {
            made++
            return Gauge(name, 1)
        }
    }
}

fun main() {
    val g = Gauge.create("fuel")
    g.bump(2)
    g.bump(3)
    println(g.report())
    println("made ${Gauge.made} limit ${Gauge.LIMIT}")
}
