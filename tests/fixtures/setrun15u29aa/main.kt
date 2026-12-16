class C {
    var x: String = ""
        set(v) = run { println(v) }
}

class D {
    var z: String = ""
        set(v) { run { println(v) } }
}

class E {
    var w: String = ""
        set(v) {
            run { println(v) }
        }
}

fun main() {
    val c = C()
    c.x = "a"
    val d = D()
    d.z = "b"
    val e = E()
    e.w = "c"
}
