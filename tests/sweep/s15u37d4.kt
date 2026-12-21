// Local classes of member functions, of `if` and nested blocks, and with supertypes: an interface, an open
// class with a constructor call, the same local name in a member and in a function, a local class in an
// `if` branch that reads a member of its class, and a local class that its member function returns.
interface Shape {
    fun area(): Int
}

open class Base(val k: Int) {
    open fun base(): Int = k
}

class Holder(val seed: Int) {
    fun fill(k: Int): Int {
        class Local(val n: Int) {
            fun next(): Int = n + 1
        }
        return Local(k).next()
    }

    fun shapes(): Int {
        class Sq(val n: Int) : Shape {
            override fun area(): Int = n * n
        }
        class Sub(val n: Int) : Base(n) {
            fun twice(): Int = base() * 2
        }
        return Sq(seed).area() + Sub(seed).twice()
    }
}

fun choose(flag: Int): String {
    if (flag > 0) {
        class Tick(val n: Int) {
            fun next(): String = "tick" + (n + 1)
        }
        return Tick(flag).next()
    }
    return "none"
}

fun libs(m: String): String {
    class Boom(val m: String) : Exception(m) {
        fun text(): String = "boom " + m
    }
    class Job : Runnable {
        override fun run() {
            println("ran")
        }
    }
    Job().run()
    return Boom(m).text()
}

fun main() {
    println(Holder(4).fill(3))
    println(Holder(5).shapes())
    println(choose(2))
    println(choose(0))
    println(libs("x"))
}
