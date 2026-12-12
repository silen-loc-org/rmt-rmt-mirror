interface Grantor {
    val granted: Int
}

class User(override var granted: Int) : Grantor {
    fun grant(p: Int): User {
        granted = granted or p
        return this
    }

    fun bump(): Int {
        granted++
        granted += 2
        granted = 5
        return granted
    }
}

open class OpenBase(var plain: Int, open var ov: Int) {
    fun touch(): Int {
        plain = plain + 1
        ov = ov + 1
        return plain + ov
    }
}

open class OpenSub(override var ov: Int) : OpenBase(0, 0) {
    fun inc(): Int {
        ov++
        ov += 3
        return ov
    }
}

class Final(var a: Int, private var b: Int) {
    fun go(): Int {
        a = a + 1
        b = b + 1
        a++
        a += 2
        b--
        return a + b
    }
}

fun main() {
    val u = User(1)
    u.grant(2)
    println(u.bump())
    val o = OpenBase(1, 2)
    println(o.touch())
    println(Final(1, 2).go())
}
