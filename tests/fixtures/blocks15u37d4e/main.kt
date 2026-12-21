fun main() {
    try {
        class Tr(val n: Int) {
            fun next(): Int = n + 1
        }
        println(Tr(2).next())
    } catch (e: Exception) {
        println("x")
    }
    val k = number()
    when (k) {
        1 -> {
            class Wh(val n: Int) {
                fun next(): Int = n + 3
            }
            println(Wh(k).next())
        }
        else -> println("other")
    }
}

fun number(): Int = 1
