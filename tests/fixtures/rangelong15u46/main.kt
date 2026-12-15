const val MASK = 1023L

// A Long range test as the argument of an inline `require`: its temporary takes the first free slot
// of the call, before the frame of `require`'s body.
fun f(id: Int): Long {
    require(id.toLong() in 0..MASK) { "bad" }
    val k = id.toLong() shl 2
    return k
}

// The same test as a plain value: no inline frame to come first.
fun g(id: Int): Boolean {
    val ok = id.toLong() in 0..MASK
    return ok
}

fun main() {
    println(f(3))
    println(g(3))
    println(g(-1))
}
