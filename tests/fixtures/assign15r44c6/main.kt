fun f(): Int {
    var x = 1
    run { x = x + 2 }
    return x
}
fun g() {
    var x = 1
    run { x = x + 2 }
}
fun h(): Int {
    var x = 1
    run {
        x = x + 2
    }
    return x
}
fun main() { println(f()); g(); println(h()) }
