fun main() {
    val x = 3
    println(if (x in 1..2) "a" else if (x in 3..5) "b" else "c")
    val y = 9
    println(if (y > 5) (if (y < 3) "no" else "yes") else "small")
}
