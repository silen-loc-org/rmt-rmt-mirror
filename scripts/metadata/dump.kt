// Prints the Kotlin-level declarations (functions and properties with their types) of the classes
// named on the command line, read from the `kotlin.Metadata` of their class files. Run through
// scripts/metadata-diff.sh, which compiles it against kotlin-metadata-jvm of the pinned kotlinc.
// usage: java -cp <this jar>:<kotlin-metadata-jvm.jar>:<kotlin-stdlib.jar> DumpKt <class-dir> <class>...
import kotlin.metadata.jvm.KotlinClassMetadata
import kotlin.metadata.*
import java.io.File
import java.net.URLClassLoader

fun KmType.show(): String {
    val sb = StringBuilder()
    val cls = when (val c = classifier) { is KmClassifier.Class -> c.name; is KmClassifier.TypeParameter -> "TP#${c.id}"; is KmClassifier.TypeAlias -> "TA:" + c.name }
    val upper = flexibleTypeUpperBound
    if (upper != null) {
        sb.append("FLEX[").append(cls).append(" .. ").append(upper.type?.show() ?: "*").append("]")
    } else {
        sb.append(cls)
    }
    if (arguments.isNotEmpty()) sb.append("<").append(arguments.joinToString(",") { a -> a.type?.show() ?: "*" }).append(">")
    if (isNullable) sb.append("?")
    return sb.toString()
}

fun main(args: Array<String>) {
    val loader = URLClassLoader(arrayOf(File(args[0]).toURI().toURL()), Thread.currentThread().contextClassLoader)
    for (name in args.drop(1)) {
        val cls = loader.loadClass(name)
        val annotation = cls.getAnnotation(Metadata::class.java) ?: cls.annotations.firstOrNull { it.annotationClass.qualifiedName == "kotlin.Metadata" }
        println("== $name")
        if (annotation == null) { println("  (no metadata)"); continue }
        val md = KotlinClassMetadata.readLenient(annotation as Metadata)
        when (md) {
            is KotlinClassMetadata.Class -> {
                val k = md.kmClass
                println("class ${k.name}")
                for (f in k.functions) println("  fun ${f.name} : ${f.returnType.show()}")
                for (p in k.properties) println("  val ${p.name} : ${p.returnType.show()}")
            }
            is KotlinClassMetadata.FileFacade -> {
                val k = md.kmPackage
                for (f in k.functions) println("  fun ${f.name} : ${f.returnType.show()}")
                for (p in k.properties) println("  val ${p.name} : ${p.returnType.show()}")
            }
            else -> println("  other: ${md::class.simpleName}")
        }
    }
}
