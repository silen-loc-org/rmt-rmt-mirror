fun show(n: Int) = println("n=$n")

fun main() {
    run { println(1); println(2) }
    val s = run { println(listOf(4, 5).map { it * 2 }.size); println(7); "done" }
    println(s)
    run { show(3); show(4) }
    println("end")
}
