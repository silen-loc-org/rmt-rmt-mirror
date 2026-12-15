class C {
    companion object {
        val k = object : Runnable {
            override fun run() { println("k") }
        }
    }
}

object O {
    val o = object : Runnable {
        override fun run() { println("o") }
    }
}

class M {
    val m = object : Runnable {
        override fun run() { println("m") }
    }
}

fun main() {
    C.k.run()
    O.o.run()
    M().m.run()
}
