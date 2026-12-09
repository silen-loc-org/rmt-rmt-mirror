fun main() { val s: String? = "x"; s?.let { println("got $it") }; val u: String? = null; println(u?.uppercase()); println(u.orEmpty().length) }
