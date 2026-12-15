// Anonymous objects in a companion property, in a companion function, in a nested class of a companion,
// and in a member property of a plain class; each one runs and prints a stable value.
class C {
    companion object {
        val k = object : Runnable {
            override fun run() { println("k ${C.tag}") }
        }
        val tag = "tag"
        fun g(): Runnable = object : Runnable {
            override fun run() { println("g") }
        }
    }
}

class A {
    class B {
        val x = object : Runnable {
            override fun run() { println("x") }
        }
        fun f(): Runnable = object : Runnable {
            override fun run() { println("f") }
        }
    }
    companion object {
        class N {
            val y = object : Runnable {
                override fun run() { println("y") }
            }
        }
    }
}

class M {
    val m = object : Runnable {
        override fun run() { println("m ${M::class.simpleName}") }
    }
}

fun main() {
    C.k.run()
    C.g().run()
    A.B().x.run()
    A.B().f().run()
    A.Companion.N().y.run()
    M().m.run()
}
