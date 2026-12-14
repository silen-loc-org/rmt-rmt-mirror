// Row 15u37i3a: a block of `init` on one line, last in a constructor, has no `nop` before the return unless its
// last statement is an inline call; a multi-line block has one.
class A(var t: Int) {
    init { t += 1 }
}

class B(v: Int) {
    var t = v
    init {
        t += 1
    }
}

class C(v: Int) {
    var t = v
    init { t += 1 }
    val z = 2
}

class D(v: Int) {
    var t = v
    init {
        t += 1
    }
    val z = 2
}

class E(v: Int) {
    var t = v
    init { println("e $t") }
}

fun main() {
    println(A(1).t + B(2).t + C(3).t + D(4).t + E(5).t)
}
