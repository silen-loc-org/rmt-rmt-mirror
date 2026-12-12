const val TOP_LIMIT: Int = 7
const val TOP_NAME = "top"

class Gauge {
    companion object {
        const val LIMIT = 9
        const val BIG = 10000000000L
        const val CH = 'x'
        const val FLAG = true
        const val TEXT = "txt"
        const val RATE = 1.0
        const val HALF = 0.5
    }

    fun own(): String = "own ${LIMIT} ${TEXT}"
}

object Settings {
    const val MODE = 3
}

fun main() {
    println("limit ${Gauge.LIMIT}")
    println("${Gauge.LIMIT}")
    println("a ${Gauge.LIMIT} b")
    println("${Gauge.BIG} ${Gauge.CH} ${Gauge.FLAG} ${Gauge.RATE} ${Gauge.HALF}")
    println("${Gauge.TEXT}!")
    println("${Settings.MODE}${TOP_LIMIT}${TOP_NAME}")
    println("x" + Gauge.TEXT)
    println(Gauge.TEXT + "y")
    println("p" + Gauge.LIMIT)
    println("q" + Gauge.CH)
    println(Gauge.RATE.toString() + "z")
    println(Gauge().own())
}
