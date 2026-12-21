fun r1(x: Int) {
    run {
        println(x)
        5
    }
}
fun r2(x: Int) {
    run {
        println(x)
        "x".length
    }
}
fun r5(x: Int) {
    run {
        println(x)
        println(x + 1)
        8
    }
}
fun main() {
    r1(1); r2(2); r5(3)
}
