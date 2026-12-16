fun show(n: Int) = println("n=$n")

fun main() {
    run { show(3); show(4) }
    println("end")
}
