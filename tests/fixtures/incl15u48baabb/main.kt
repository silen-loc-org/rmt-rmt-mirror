var counter = 0

class Box

fun d() {
    Box().also { counter++; counter++ }
}

fun e() { counter++ }

fun main() {
    d()
    e()
    println(counter)
}
