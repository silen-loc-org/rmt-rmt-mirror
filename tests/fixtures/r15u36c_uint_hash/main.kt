fun hash32(s: String): UInt {
    var h = 2166136261u
    for (ch in s) {
        h = h xor ch.code.toUInt()
    }
    return h
}

fun a2(u: UInt, c: Char): UInt {
    val h = u xor c.code.toUInt()
    return h
}

fun main() {
    println(hash32("kotlin"))
    println(a2(3u, 'c'))
}
