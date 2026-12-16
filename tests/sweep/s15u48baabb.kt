var counter = 0
var big = 0L

class Box

fun bump() {
    Box().also { counter++; counter++ }
}

fun bumpBig() {
    Box().also { big++; big++; big += 2L }
}

fun plain() { counter++ }

fun main() {
    bump()
    bump()
    bumpBig()
    plain()
    println(counter)
    println(big)
}
