// Row 15u38u2p: the value of a `count++` that ends a branch of a Unit `if` (the other branch assigns) is kept and popped.
class R {
    var count = 0
    var head = 0

    fun f(c: Int) {
        if (c > 0) {
            count++
        } else {
            head = 1
        }
    }
}

fun main() {
    val r = R()
    r.f(1)
    println(r.count)
}
