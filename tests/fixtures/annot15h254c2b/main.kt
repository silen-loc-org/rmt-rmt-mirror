@Target(AnnotationTarget.FUNCTION, AnnotationTarget.PROPERTY_GETTER, AnnotationTarget.PROPERTY, AnnotationTarget.PROPERTY_SETTER)
annotation class Multi

@Target(AnnotationTarget.TYPE, AnnotationTarget.CLASS, AnnotationTarget.FIELD)
@Retention(AnnotationRetention.BINARY)
annotation class Bin

@Retention(AnnotationRetention.RUNTIME)
@Target(AnnotationTarget.CLASS, AnnotationTarget.VALUE_PARAMETER, AnnotationTarget.TYPE_PARAMETER, AnnotationTarget.CONSTRUCTOR, AnnotationTarget.LOCAL_VARIABLE)
annotation class Rt

@Target(AnnotationTarget.CLASS, AnnotationTarget.EXPRESSION)
@Retention(AnnotationRetention.SOURCE)
annotation class Src

@Retention(AnnotationRetention.BINARY)
annotation class OnlyBin

annotation class Mark

@Target(AnnotationTarget.CLASS)
@Mark
annotation class Marked

@Mark
@Target(AnnotationTarget.ANNOTATION_CLASS, AnnotationTarget.CLASS)
annotation class MarkedFirst

@Bin
class X

@Rt
@Src
class Y

@OnlyBin
class Z

fun main() {
    println("ok")
}
