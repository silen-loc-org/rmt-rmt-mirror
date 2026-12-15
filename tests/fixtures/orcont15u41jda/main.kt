fun skip(ch: Char): Boolean {
    var n = 0
    for (c in "abzqx") {
        if (c == 'z' || c == 'q') continue
        n++
    }
    return ch == 'a' || ch == 'b' || ch == 'c'
}

fun main() {
    println(skip('a'))
    println(skip('x'))
}
