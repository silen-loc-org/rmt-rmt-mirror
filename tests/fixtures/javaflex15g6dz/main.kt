package p

import java.util.Collections
class E {
 val a = Collections.singletonList("a")
 val b = ThreadLocal.withInitial { "x" }
 val s = StringBuilder().append("a").toString()
 val u = System.lineSeparator()
 private val v = StringBuilder().toString()
 fun f() = StringBuilder().toString()
 fun g() = ThreadLocal.withInitial { "x" }
}
