package p

import java.security.MessageDigest
import java.util.concurrent.Callable

fun digest(): MessageDigest = ThreadLocal.withInitial { MessageDigest.getInstance("MD5") }.get()
fun r(x: Runnable) = x.run()
fun f() = r { println(1) }
fun c(name: String): String = Callable { name + "!" }.call()
fun interface Act { fun go(s: String): Int }
fun act(a: Act) = a.go("x")
fun g(n: Int) = act { it.length + n }
