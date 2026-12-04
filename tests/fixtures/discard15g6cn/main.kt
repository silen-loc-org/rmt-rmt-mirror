package p
fun interface EF : ((String) -> Unit) -> ((String) -> Unit)
fun h(l: List<String>) { l.get(0) }
fun h2(e: EF, n: (String) -> Unit) { e(n) }
fun h3(e: EF, n: (String) -> Unit) { e.invoke(n) }
fun h4(e: (Int) -> String) { e(1) }
fun foo(s: String) {}
fun <T> gen(t: T): T = t
val list: MutableList<String> = mutableListOf()
fun la(next: (String) -> Unit): (String) -> Unit = { s -> next(s) }
fun lb(): (String) -> Unit = { s -> println(s) }
fun lc(): (String) -> Unit = { s -> foo(s) }
fun ld(): (String) -> Unit = { s -> list.add(s) }
fun lf(next: (String) -> Unit): (String) -> Unit = { s -> next.invoke(s) }
fun lg(next: (String) -> Unit): (String) -> Unit = { s -> foo(s); next(s) }
