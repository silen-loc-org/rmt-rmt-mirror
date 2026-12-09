fun stepVariable(n: Int, s: Int) {
    for (i in 0..n step s) print(i)
}

fun main() {
    stepVariable(5, 2)
}
