interface I { val zz: Int get() = 1; fun aa(): Int = 2; val mm: Int get() = 3; fun bb(): Int = 4 }
interface J { val a: Int; fun b(): Int; val c: Int get() = 5; fun d(): Int = 7; val e: Int }
enum class E(val code: Int) { A(1); fun aa() = code + 6; fun bb() = code + 8 }
class C : I { override val zz = 9; override fun aa() = 0; override val mm = 0; override fun bb() = 0 }
class X : J { override val a = 1; override fun b() = 2; override val e = 3 }

fun main() {
    val c = object : I {}
    val x = X()
    println(c.zz + c.aa() + c.mm + c.bb() + E.A.aa() + E.A.bb() + x.a + x.b() + x.c + x.d() + x.e)
}
