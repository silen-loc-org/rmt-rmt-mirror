class A {
    class B {
        val x = object : Runnable {
            override fun run() { println("x") }
        }
        fun f() = object : Runnable {
            override fun run() { println("f") }
        }
    }
    companion object {
        fun g() = object : Runnable {
            override fun run() { println("g") }
        }
        class N {
            val y = object : Runnable {
                override fun run() { println("y") }
            }
        }
    }
}

fun main() {
    A.B().x.run()
    A.B().f().run()
    A.g().run()
    A.Companion.N().y.run()
}
