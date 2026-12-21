fun main() {
    if (number() > 0) {
        class Tick(val n: Int) {
            fun next(): Int = n + 1
        }
        println(Tick(2).next())
    }
}

fun number(): Int = 1
