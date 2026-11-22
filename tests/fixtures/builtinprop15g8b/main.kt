enum class Color { RED, GREEN }

fun nm(): (Color) -> String = Enum<Color>::name

fun main() {
    println(nm()(Color.RED))
}
